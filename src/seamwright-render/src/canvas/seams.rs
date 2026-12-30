// SPDX-License-Identifier: GPL-3.0-only
//! Seams on the canvas: a coloured line beside each side of a seam, and picking those lines.
//!
//! The line of a side runs [`SEAM_OFFSET_PT`] points from the side, on the cloth's side of an
//! outline or hole and to the left of an inner line in the order of its segments. Sizes in points
//! are divided by the zoom, so the lines depend on the view. A seam with a side that cannot be
//! read has no line.

use glam::DVec2;
use seamwright_doc::pattern::{ContourRole, PatternGeometry, SeamSide, SideGeom};
use seamwright_doc::sewing::{SeamEnd, SeamView, SewingKinds};
use seamwright_doc::{Document, ObjectId};

use super::scene::{flatten_tolerance, rel};
use super::style::{CanvasPalette, LineInstance, Rgba, seam_hue};
use super::viewport::Viewport;

#[cfg(test)]
mod tests;

/// How far inside its side the line of a seam runs, points.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::SEAM_OFFSET_PT;
///
/// assert_eq!(SEAM_OFFSET_PT, 4.0);
/// ```
pub const SEAM_OFFSET_PT: f64 = 4.0;

/// The width of the line and notch of a seam, points.
const LINE_WIDTH: f32 = 2.0;

/// The width of the line and notch of a selected seam, points.
const SELECTED_WIDTH: f32 = 3.0;

/// The length of the notch across the start of a side's line, points.
const NOTCH_PT: f64 = 8.0;

/// The outer side of the square at each end of a selected seam's lines, points.
const END_SQUARE_PT: f64 = 6.0;

/// The width of the four lines that draw an end square, points.
const END_SQUARE_STROKE: f32 = 2.0;

/// The hue step from one seam id to the next, degrees: the golden angle, which keeps the hues of
/// ids that follow each other far apart (Vogel 1979, "A better way to construct the sunflower
/// head").
const HUE_STEP_DEGREES: f64 = 137.508;

/// The longest corner offset as a multiple of the offset of a straight part, so that the line of a
/// side does not run far off at a very sharp corner.
const MITRE_LIMIT: f64 = 4.0;

/// How seams are drawn.
///
/// # Examples
///
/// ```
/// use seamwright_render::canvas::SeamStyle;
///
/// let style = SeamStyle { selected: &[], check_mm: Some(3.0) };
/// assert!(style.selected.is_empty());
/// ```
#[derive(Debug, Clone, Copy)]
pub struct SeamStyle<'a> {
    /// The selected seams.
    pub selected: &'a [ObjectId],
    /// The difference between the lengths of a seam's sides, millimetres, above which the seam
    /// takes the warning colour; [`None`] for no check.
    pub check_mm: Option<f64>,
}

/// A seam under a pointer position.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_render::canvas::SeamHit;
///
/// let seam = ObjectId::from_raw(1).unwrap();
/// let hit = SeamHit { seam, side: 0, fraction: 0.5, end: None, distance_mm: 1.0 };
/// assert!(hit.end.is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamHit {
    /// The seam.
    pub seam: ObjectId,
    /// The side that was hit, 0 or 1.
    pub side: usize,
    /// The share of the side, 0 to 1, at the hit.
    pub fraction: f64,
    /// The end that was hit, or [`None`] for the line.
    pub end: Option<SeamEnd>,
    /// The distance from the pointer to the drawn line or end, millimetres.
    pub distance_mm: f64,
}

/// A seam whose two sides can be read.
struct Readable<'a> {
    /// The seam object.
    id: ObjectId,
    /// Its values.
    view: SeamView,
    /// Its sides read against the geometry.
    sides: [SideGeom<'a>; 2],
}

/// The line of one side as it is drawn.
struct Drawn {
    /// The corners of the polyline from the side's start to its end, pattern millimetres.
    points: Vec<DVec2>,
    /// The share of the side at each of `points`.
    shares: Vec<f64>,
    /// The unit normal of the side at its start, toward the line.
    start_normal: DVec2,
}

/// The seams of `document` whose sides can be read against `geometry`, in ascending id order.
fn readable<'a>(
    document: &'a Document,
    geometry: &'a PatternGeometry,
) -> impl Iterator<Item = Readable<'a>> {
    let kind = SewingKinds::new().seam;
    document
        .objects()
        .filter(move |object| *object.kind() == kind)
        .filter_map(|object| {
            let view = SeamView::read(object).ok()?;
            let [a, b] = &view.sides;
            let sides = [SideGeom::read(geometry, a)?, SideGeom::read(geometry, b)?];
            Some(Readable {
                id: object.id(),
                view,
                sides,
            })
        })
}

/// The drawn line of `side`, walked in the order of its contour's segments when `forward` is set.
/// A corner of the side is mitred, so each straight part keeps its distance from the side.
fn drawn(side: &SideGeom<'_>, forward: bool, view: &Viewport) -> Drawn {
    let contour = side.contour();
    // A positive signed area is a counter-clockwise contour, whose inside is on its left. The
    // cloth is inside an outline and outside a hole.
    let counter_clockwise = || contour.path.signed_area().is_some_and(|area| area > 0.0);
    let cloth_on_left = match contour.role {
        ContourRole::Outline => counter_clockwise(),
        ContourRole::Hole => !counter_clockwise(),
        ContourRole::Internal => true,
    };
    let toward_line = if cloth_on_left == forward { 1.0 } else { -1.0 };
    let offset_mm = SEAM_OFFSET_PT / view.zoom;

    let mut along = side.polyline(flatten_tolerance(view.zoom_band()));
    // A repeated point has no direction.
    along.dedup();
    let normals: Vec<DVec2> = along
        .windows(2)
        .map(|w| (w[1] - w[0]).normalize_or_zero().perp() * toward_line)
        .collect();
    let mut walked = vec![0.0];
    for w in along.windows(2) {
        walked.push(walked[walked.len() - 1] + w[0].distance(w[1]));
    }
    let total = walked[walked.len() - 1];
    let points = along
        .iter()
        .enumerate()
        .map(|(i, &point)| {
            let before = normals[i.saturating_sub(1)];
            let after = normals[i.min(normals.len() - 1)];
            let spread = (1.0 + before.dot(after)).max(2.0 / (MITRE_LIMIT * MITRE_LIMIT));
            point + (before + after) / spread * offset_mm
        })
        .collect();
    Drawn {
        points,
        shares: walked.iter().map(|length| length / total).collect(),
        start_normal: normals[0],
    }
}

/// The colour of the lines of `seam`: red, green, blue and alpha in sRGB, each 0 to 1. The hue
/// comes from the seam's id.
///
/// # Examples
///
/// ```
/// use seamwright_doc::ObjectId;
/// use seamwright_render::canvas::{CanvasPalette, seam_colour};
///
/// let palette = CanvasPalette::light();
/// let id = |n| ObjectId::from_raw(n).unwrap();
/// assert_ne!(seam_colour(id(1), &palette), seam_colour(id(2), &palette));
/// ```
pub fn seam_colour(seam: ObjectId, palette: &CanvasPalette) -> [f32; 4] {
    let hue = (seam.raw() as f64 * HUE_STEP_DEGREES) % 360.0;
    seam_hue(hue, palette).0.map(|c| f32::from(c) / 255.0)
}

/// The lines of every seam of `document`, positions relative to `origin`: for each side a line
/// beside it and a notch across the line's start. A selected seam has wider lines and a square at
/// each end of each side. A seam whose sides differ in length by more than `style.check_mm` takes
/// the warning colour.
///
/// The sizes depend on the zoom, so a caller rebuilds the lines when the view changes.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, dvec2};
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{CanvasPalette, SeamStyle, Viewport, seam_lines};
///
/// let document = Document::new();
/// let geometry = PatternGeometry::build(&document);
/// let view = Viewport::new(dvec2(100.0, 100.0));
/// let style = SeamStyle { selected: &[], check_mm: None };
/// let palette = CanvasPalette::light();
/// let lines = seam_lines(&document, &geometry, &view, &style, DVec2::ZERO, &palette);
/// assert!(lines.is_empty());
/// ```
pub fn seam_lines(
    document: &Document,
    geometry: &PatternGeometry,
    view: &Viewport,
    style: &SeamStyle<'_>,
    origin: DVec2,
    palette: &CanvasPalette,
) -> Vec<LineInstance> {
    let mut lines = Vec::new();
    for seam in readable(document, geometry) {
        let [a, b] = &seam.sides;
        let differs = style
            .check_mm
            .is_some_and(|allowed| (a.length_mm() - b.length_mm()).abs() > allowed);
        let colour = if differs {
            palette.warning
        } else {
            Rgba(seam_colour(seam.id, palette).map(|c| (c * 255.0).round() as u8))
        };
        let selected = style.selected.contains(&seam.id);
        let width = if selected { SELECTED_WIDTH } else { LINE_WIDTH };
        let mut add = |from: DVec2, to: DVec2, width: f32| {
            lines.push(LineInstance {
                a: rel(from, origin),
                b: rel(to, origin),
                width,
                colour,
            });
        };
        for (side, stored) in seam.sides.iter().zip(&seam.view.sides) {
            let Drawn {
                points,
                start_normal,
                ..
            } = drawn(side, stored.forward, view);
            for w in points.windows(2) {
                add(w[0], w[1], width);
            }
            let (start, end) = (points[0], points[points.len() - 1]);
            let half_notch = start_normal * (NOTCH_PT / 2.0 / view.zoom);
            add(start - half_notch, start + half_notch, width);
            if selected {
                // The centres of the four lines lie inside the square by half their width.
                let half = (END_SQUARE_PT - f64::from(END_SQUARE_STROKE)) / 2.0 / view.zoom;
                for centre in [start, end] {
                    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                        .map(|(x, y)| centre + DVec2::new(x, y) * half);
                    for i in 0..4 {
                        add(corners[i], corners[(i + 1) % 4], END_SQUARE_STROKE);
                    }
                }
            }
        }
    }
    lines
}

/// The pattern point in mm of the drawn line of `side` at `fraction` of the side's length, or
/// `None` for a side that cannot be read. A `fraction` of 0 is the end `from` of the side and 1
/// the end `to`. The line runs [`SEAM_OFFSET_PT`] from the side at the zoom of `view`.
///
/// # Examples
///
/// ```
/// use glam::dvec2;
/// use seamwright_doc::{Document, ObjectId};
/// use seamwright_doc::pattern::{ContourPlace, PatternGeometry, SeamSide};
/// use seamwright_render::canvas::{Viewport, seam_point};
///
/// let geometry = PatternGeometry::build(&Document::new());
/// let id = ObjectId::from_raw(1).unwrap();
/// let place = |fraction| ContourPlace { segment: id, fraction };
/// let side = SeamSide { contour: id, from: place(0.0), to: place(1.0), forward: true };
/// let view = Viewport::new(dvec2(800.0, 600.0));
/// assert_eq!(seam_point(&geometry, &side, 0.5, &view), None);
/// ```
pub fn seam_point(
    geometry: &PatternGeometry,
    side: &SeamSide,
    fraction: f64,
    view: &Viewport,
) -> Option<DVec2> {
    let line = drawn(&SideGeom::read(geometry, side)?, side.forward, view);
    let shares = &line.shares;
    let after = shares
        .iter()
        .position(|&share| share >= fraction)
        .unwrap_or(shares.len() - 1)
        .max(1);
    let span = shares[after] - shares[after - 1];
    let t = if span > 0.0 {
        ((fraction - shares[after - 1]) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some(line.points[after - 1].lerp(line.points[after], t))
}

/// The seam under `at`, measured to the drawn lines of `seam_lines`, within `tolerance_mm`. An
/// end within the tolerance wins over any line; among lines, or among ends, the nearest wins and
/// the lower seam id wins a tie. Ends are hit only on the seams of `selected`. A locked seam is
/// not picked, as locked pieces are not.
///
/// # Examples
///
/// ```
/// use glam::{DVec2, dvec2};
/// use seamwright_doc::Document;
/// use seamwright_doc::pattern::PatternGeometry;
/// use seamwright_render::canvas::{Viewport, pick_seam};
///
/// let document = Document::new();
/// let geometry = PatternGeometry::build(&document);
/// let view = Viewport::new(dvec2(100.0, 100.0));
/// assert!(pick_seam(&document, &geometry, &view, DVec2::ZERO, 2.0, &[]).is_none());
/// ```
pub fn pick_seam(
    document: &Document,
    geometry: &PatternGeometry,
    view: &Viewport,
    at: DVec2,
    tolerance_mm: f64,
    selected: &[ObjectId],
) -> Option<SeamHit> {
    let mut nearest_end: Option<SeamHit> = None;
    let mut nearest_line: Option<SeamHit> = None;
    // The seams come in ascending id order and only a smaller distance replaces a hit, so the
    // lower id keeps a tie.
    let keep = |best: &mut Option<SeamHit>, hit: SeamHit| {
        if hit.distance_mm <= tolerance_mm && best.is_none_or(|b| hit.distance_mm < b.distance_mm) {
            *best = Some(hit);
        }
    };
    for seam in readable(document, geometry).filter(|seam| !seam.view.locked) {
        for (index, (side, stored)) in seam.sides.iter().zip(&seam.view.sides).enumerate() {
            let line = drawn(side, stored.forward, view);
            let hit = |fraction, end, distance_mm| SeamHit {
                seam: seam.id,
                side: index,
                fraction,
                end,
                distance_mm,
            };
            if selected.contains(&seam.id) {
                let last = line.points.len() - 1;
                for (end, point, fraction) in [
                    (SeamEnd::From, line.points[0], 0.0),
                    (SeamEnd::To, line.points[last], 1.0),
                ] {
                    keep(
                        &mut nearest_end,
                        hit(fraction, Some(end), point.distance(at)),
                    );
                }
            }
            for (w, shares) in line.points.windows(2).zip(line.shares.windows(2)) {
                let span = w[1] - w[0];
                // A mitre can put two corners on one point, which leaves no span to divide by.
                let t = if span.length_squared() > 0.0 {
                    ((at - w[0]).dot(span) / span.length_squared()).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let fraction = shares[0] + (shares[1] - shares[0]) * t;
                keep(
                    &mut nearest_line,
                    hit(fraction, None, (w[0] + span * t).distance(at)),
                );
            }
        }
    }
    nearest_end.or(nearest_line)
}
