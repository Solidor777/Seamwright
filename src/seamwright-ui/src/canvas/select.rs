// SPDX-License-Identifier: GPL-3.0-only
//! Selection on the canvas: what a press picks, how a click, a Shift-click, a box, a lasso and a
//! double-click change the selection, the list an Alt-click opens, which object a right-click is about, and the order in
//! which the select-next and select-previous commands step through objects.
//!
//! In piece mode and point mode the lines and ends of seams are picked too (`under`). A seam is
//! never taken by a box or a lasso.
//!
//! A pick uses a tolerance of `PICK_TOLERANCE_POINTS` screen points, converted to millimetres
//! by dividing by the zoom, so the grip on a line stays the same on screen at every zoom.

use std::collections::BTreeSet;

use egui::{Event, PointerButton, Pos2, Rect};
use glam::{DVec2, dvec2};
use seamwright_doc::pattern::{PatternGeometry, SegmentShape};
use seamwright_doc::{Document, ObjectId, ParamName, ParamValues, Value};
use seamwright_geom::Aabb;
use seamwright_render::canvas::{
    PickFilter, PickTarget, RubberBand, SeamHit, Viewport, box_select, lasso_select, pick,
    pick_all, pick_any, pick_seam, target_id,
};

use super::overlap::OverlapList;
use super::shared::CanvasMode;

/// The distance from a pointer position within which an object is picked, in screen points.
const PICK_TOLERANCE_POINTS: f64 = 6.0;

/// The longest time between two clicks that make a double-click, in seconds.
pub(crate) const DOUBLE_CLICK_SECONDS: f64 = 0.5;

/// The distance the pointer must move between two samples of a lasso, in screen points.
const LASSO_SAMPLE_POINTS: f32 = 2.0;

/// The distance the pointer may move between press and release for the pair to be a click, in
/// screen points.
pub(crate) const CLICK_SLOP_POINTS: f32 = 4.0;

/// The kinds of object a click, a box and a hover reach in `mode`: pieces and internal contours
/// in piece mode, points, segments and the handles of selected segments in point mode, segments
/// in curvature mode.
pub(super) fn filter_for(mode: CanvasMode) -> PickFilter {
    match mode {
        CanvasMode::Pieces => PickFilter {
            pieces: true,
            contours: true,
            guides: true,
            ..PickFilter::default()
        },
        CanvasMode::Points => PickFilter {
            points: true,
            segments: true,
            handles: true,
            ..PickFilter::default()
        },
        CanvasMode::Curvature => PickFilter {
            segments: true,
            ..PickFilter::default()
        },
        CanvasMode::Measure | CanvasMode::Walk => PickFilter::default(),
    }
}

/// The pick tolerance of `view` in millimetres.
pub(super) fn tolerance_mm(view: &Viewport) -> f64 {
    PICK_TOLERANCE_POINTS / view.zoom
}

/// What a pointer position is on: an object of the pattern, or a seam.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Under {
    /// A piece, contour, segment, point, handle or guide.
    Object(PickTarget),
    /// The line or an end of a seam.
    Seam(SeamHit),
}

impl Under {
    /// The object a click here selects.
    pub(super) fn id(self) -> ObjectId {
        match self {
            Under::Object(target) => target_id(target),
            Under::Seam(hit) => hit.seam,
        }
    }
}

/// The distance in millimetres from `at` to the nearest edge of a contour of `geometry`, leaving
/// out locked contours unless `locked` is set.
fn edge_distance(geometry: &PatternGeometry, at: DVec2, locked: bool) -> Option<f64> {
    geometry
        .pieces()
        .iter()
        .flat_map(|piece| std::iter::once(&piece.outline).chain(&piece.internals))
        .filter(|contour| locked || !geometry.is_locked(contour.id))
        .map(|contour| contour.path.closest(at).distance)
        .min_by(f64::total_cmp)
}

/// What is under the pattern point `at` in `mode`. Locked objects are reached when `locked` is
/// set; a locked seam never is. `seams` is the document whose seams can be picked, or `None` while
/// they are hidden. Seam ends are reached only on the seams of `selection`.
///
/// Seams are picked in piece mode and point mode. A handle or guide within the tolerance wins over
/// a seam, and so does a point, unless an end of a selected seam is nearer than the point. An edge
/// of a contour that is at least as near as the seam's line wins over the line.
/// An end of a seam wins over an edge. A seam's line wins over the inside of a piece.
pub(super) fn under(
    geometry: &PatternGeometry,
    seams: Option<&Document>,
    view: &Viewport,
    at: DVec2,
    mode: CanvasMode,
    selection: &[ObjectId],
    locked: bool,
) -> Option<Under> {
    let filter = filter_for(mode);
    let tolerance = tolerance_mm(view);
    let object = if locked {
        pick_any(geometry, at, tolerance, &filter, selection)
    } else {
        pick(geometry, at, tolerance, &filter, selection)
    };
    let seam = seams
        .filter(|_| matches!(mode, CanvasMode::Pieces | CanvasMode::Points))
        .and_then(|document| pick_seam(document, geometry, view, at, tolerance, selection));
    let Some(seam) = seam else {
        return object.map(Under::Object);
    };
    let seam_wins = match object {
        // Only a selected seam has ends to hit.
        Some(PickTarget::Point(id)) => {
            seam.end.is_some()
                && geometry
                    .point(id)
                    .is_some_and(|point| seam.distance_mm < point.distance(at))
        }
        Some(PickTarget::Handle { .. } | PickTarget::Guide(_)) => false,
        _ => {
            seam.end.is_some()
                || edge_distance(geometry, at, locked)
                    .is_none_or(|edge| edge > tolerance || seam.distance_mm < edge)
        }
    };
    if seam_wins {
        Some(Under::Seam(seam))
    } else {
        object.map(Under::Object)
    }
}

/// Which object an unlock entry for a right-clicked object unlocks, and so how the entry reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UnlockKind {
    /// The right-clicked object holds the lock itself.
    Object,
    /// The lock is on the piece that owns the right-clicked object.
    Piece,
    /// The lock is on the contour that owns the right-clicked object.
    Contour,
}

/// The object that holds the lock on `target` and what it is relative to `target`, or `None`
/// when nothing locks it. The target comes first, then its piece, then its contour.
pub(super) fn unlock_target(
    geometry: &PatternGeometry,
    doc: &Document,
    target: ObjectId,
) -> Option<(ObjectId, UnlockKind)> {
    let holds = |id: ObjectId| {
        let name = ParamName::new("locked").expect("the parameter name is valid");
        doc.object(id)
            .and_then(|object| object.value(&name))
            .is_some_and(|value| matches!(value, Value::Bool(true)))
    };
    if holds(target) {
        return Some((target, UnlockKind::Object));
    }
    let owner = geometry.owner(target)?;
    if holds(owner.piece) {
        return Some((owner.piece, UnlockKind::Piece));
    }
    owner
        .contour
        .filter(|contour| holds(*contour))
        .map(|contour| (contour, UnlockKind::Contour))
}

/// The parameters of a run of the lock or unlock command for `object`.
pub(super) fn objects_params(object: ObjectId) -> ParamValues {
    let name = ParamName::new("objects").expect("the parameter name is valid");
    ParamValues::from([(name, Value::RefList(vec![object]))])
}

/// What one frame of the canvas gives the selection logic.
pub(super) struct Frame<'a> {
    /// The input events of the frame, oldest first.
    pub(super) events: &'a [Event],
    /// The canvas area on screen.
    pub(super) rect: Rect,
    /// The part of the pattern plane shown.
    pub(super) view: &'a Viewport,
    /// The geometry of the shown document, if any.
    pub(super) geometry: Option<&'a PatternGeometry>,
    /// What a click picks.
    pub(super) mode: CanvasMode,
    /// The selection now.
    pub(super) selection: &'a [ObjectId],
    /// The document whose seams can be picked, or `None` while they are hidden.
    pub(super) seams: Option<&'a Document>,
    /// The pointer position, when the pointer is over the canvas and nothing covers it.
    pub(super) pointer: Option<Pos2>,
    /// Whether a press may be read: no pan gesture is held.
    pub(super) active: bool,
    /// Whether a tool runs. A running tool owns the primary button, so it starts no selection and
    /// no hover; a secondary press still records the object it is on.
    pub(super) tool_running: bool,
    /// Whether the running tool holds a begun action, which a right-click leaves the selection
    /// alone for.
    pub(super) action_begun: bool,
    /// Whether a drag from empty canvas draws a lasso instead of a box.
    pub(super) lasso: bool,
    /// The time of the frame in seconds, from any fixed start.
    pub(super) time: f64,
}

/// A held primary button.
struct Press {
    /// Where the button went down, on screen. The click slop is measured from it.
    start: Pos2,
    /// The pattern point under the press, in millimetres. It stays fixed while the view moves.
    start_world: DVec2,
    /// Where the pointer is now.
    current: Pos2,
    /// The object or seam under the press, or `None` on empty canvas.
    hit: Option<Under>,
    /// Whether Shift was held at the press.
    shift: bool,
    /// Whether the pointer has moved beyond the click slop.
    moved: bool,
    /// The lasso so far, in millimetres: the press and a sample each `LASSO_SAMPLE_POINTS`
    /// screen points of movement. Empty unless the press started a lasso.
    lasso: Vec<DVec2>,
    /// Where the last lasso sample was taken, on screen.
    last_sample: Pos2,
}

/// A point edit that a click on a segment asks for in point mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum PointEdit {
    /// Add a point on `segment` at `distance` millimetres from its start.
    Insert {
        /// The segment to split.
        segment: ObjectId,
        /// The length from the start of the segment, in millimetres.
        distance: f64,
    },
    /// Add a curve point to `segment` where it passes closest to `at`.
    CurvePoint {
        /// The line or spline that gains the point.
        segment: ObjectId,
        /// The clicked position, in millimetres.
        at: DVec2,
    },
}

/// What the canvas remembers between frames about selecting.
#[derive(Default)]
pub(super) struct SelectState {
    /// The point edits that clicks asked for and the view has not run yet, oldest first.
    pub(super) edits: Vec<PointEdit>,
    /// The held primary button, if any.
    press: Option<Press>,
    /// The object or seam under the pointer.
    pub(super) hover: Option<Under>,
    /// What the last right-click was on, or `None` after a right-click on empty canvas.
    pub(super) context: Option<Under>,
    /// Where the held secondary button went down, on screen. Its release within the click slop
    /// is a right-click.
    secondary_start: Option<Pos2>,
    /// Tells a double-click from two clicks.
    clicks: ClickPairs,
    /// The overlap list an Alt-click opened, until a choice or Escape closes it.
    pub(super) overlap: Option<OverlapList>,
}

/// Where and when the last click that could start a double-click happened.
#[derive(Default)]
pub(super) struct ClickPairs(Option<(Pos2, f64)>);

impl ClickPairs {
    /// Records a click released at `pos` at time `time` and says whether it completes a
    /// double-click: a second click within `DOUBLE_CLICK_SECONDS` and the click slop of the first.
    pub(super) fn completes_pair(&mut self, pos: Pos2, time: f64) -> bool {
        let double = self.0.is_some_and(|(at, when)| {
            time - when <= DOUBLE_CLICK_SECONDS && (pos - at).length() <= CLICK_SLOP_POINTS
        });
        self.0 = if double { None } else { Some((pos, time)) };
        double
    }
}

/// The pattern-plane position of the screen position `at` in a canvas whose top-left corner is
/// `rect.min`.
pub(super) fn world_of(view: &Viewport, rect: Rect, at: Pos2) -> DVec2 {
    let local = at - rect.min;
    view.to_world(dvec2(f64::from(local.x), f64::from(local.y)))
}

/// The selection after a click on `hit`: with Shift the hit is toggled and an added hit becomes
/// primary, and Shift on empty canvas changes nothing; without Shift the hit alone, or nothing.
fn after_click(selection: &[ObjectId], hit: Option<Under>, shift: bool) -> Vec<ObjectId> {
    let Some(id) = hit.map(Under::id) else {
        return if shift {
            selection.to_vec()
        } else {
            Vec::new()
        };
    };
    if !shift {
        return vec![id];
    }
    if selection.contains(&id) {
        selection
            .iter()
            .copied()
            .filter(|other| *other != id)
            .collect()
    } else {
        selection.iter().copied().chain([id]).collect()
    }
}

impl SelectState {
    /// Reads the events of `frame` and returns the selection they ask for, or `None` when the
    /// selection stays as it is.
    ///
    /// A press that lands on an object and moves does nothing. A press on empty canvas that moves
    /// draws a box, and its release selects what the box encloses; Shift adds to the selection.
    /// A secondary press records the object under it. When no action is begun and the secondary button
    /// is released within `CLICK_SLOP_POINTS` of the press, a recorded object that is unlocked
    /// and not in the selection becomes the whole selection; a locked or selected object, empty
    /// canvas, a drag or a begun action leaves the selection as it is.
    pub(super) fn update(&mut self, frame: &Frame<'_>) -> Option<Vec<ObjectId>> {
        let mut result = None;
        let filter = filter_for(frame.mode);
        let tolerance = tolerance_mm(frame.view);
        for event in frame.events {
            match event {
                Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                } if frame.active && frame.pointer.is_some() && frame.rect.contains(*pos) => {
                    let at = world_of(frame.view, frame.rect, *pos);
                    match button {
                        PointerButton::Primary
                            if !frame.tool_running
                                && modifiers.alt
                                && let Some(edit) = curve_point_edit(frame, at, tolerance) =>
                        {
                            self.edits.push(edit);
                            self.overlap = None;
                        }
                        PointerButton::Primary if !frame.tool_running && modifiers.alt => {
                            let hits = frame.geometry.map_or_else(Vec::new, |geometry| {
                                pick_all(geometry, at, tolerance, &filter, &[])
                            });
                            self.overlap =
                                (!hits.is_empty()).then_some(OverlapList { at: *pos, hits });
                        }
                        PointerButton::Primary if !frame.tool_running => {
                            let hit = frame.geometry.and_then(|geometry| {
                                under(
                                    geometry,
                                    frame.seams,
                                    frame.view,
                                    at,
                                    frame.mode,
                                    frame.selection,
                                    false,
                                )
                            });
                            self.press = Some(Press {
                                start: *pos,
                                start_world: at,
                                current: *pos,
                                hit,
                                shift: modifiers.shift,
                                moved: false,
                                lasso: if frame.lasso && hit.is_none() {
                                    vec![at]
                                } else {
                                    Vec::new()
                                },
                                last_sample: *pos,
                            });
                        }
                        PointerButton::Secondary => {
                            self.context = frame.geometry.and_then(|geometry| {
                                under(geometry, frame.seams, frame.view, at, frame.mode, &[], true)
                            });
                            self.secondary_start = Some(*pos);
                        }
                        _ => {}
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Secondary,
                    pressed: false,
                    ..
                } => {
                    let start = self.secondary_start.take();
                    if !frame.action_begun
                        && start.is_some_and(|start| (*pos - start).length() < CLICK_SLOP_POINTS)
                        && let Some(target) = self.context
                        && let Some(geometry) = frame.geometry
                    {
                        let id = target.id();
                        if !geometry.is_locked(id) && !frame.selection.contains(&id) {
                            result = Some(vec![id]);
                        }
                    }
                }
                Event::PointerMoved(pos) => {
                    if let Some(press) = &mut self.press {
                        press.current = *pos;
                        press.moved |= (*pos - press.start).length() >= CLICK_SLOP_POINTS;
                        if !press.lasso.is_empty()
                            && (*pos - press.last_sample).length() >= LASSO_SAMPLE_POINTS
                        {
                            press.lasso.push(world_of(frame.view, frame.rect, *pos));
                            press.last_sample = *pos;
                        }
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    if let Some(press) = self.press.take() {
                        if press.moved && press.hit.is_some() {
                            continue;
                        }
                        let current = selection_now(&result, frame.selection);
                        let double = !press.moved && self.clicks.completes_pair(*pos, frame.time);
                        result = Some(match press.hit {
                            Some(Under::Object(PickTarget::Point(id))) if double => {
                                owner_piece(frame.geometry, id).map_or(current, |piece| vec![piece])
                            }
                            Some(Under::Object(PickTarget::Segment { segment, t, .. }))
                                if double =>
                            {
                                let length = frame
                                    .geometry
                                    .and_then(|g| g.edge(segment))
                                    .map(|e| e.length);
                                if let Some(length) = length {
                                    self.edits.push(PointEdit::Insert {
                                        segment,
                                        distance: t * length,
                                    });
                                }
                                current
                            }
                            _ => self.finish(frame, &press, *pos, current),
                        });
                    }
                }
                _ => {}
            }
        }
        self.hover = match (self.press.as_ref(), frame.pointer, frame.geometry) {
            (None, Some(pos), Some(geometry)) if frame.active && !frame.tool_running => {
                let at = world_of(frame.view, frame.rect, pos);
                under(
                    geometry,
                    frame.seams,
                    frame.view,
                    at,
                    frame.mode,
                    frame.selection,
                    false,
                )
            }
            _ => None,
        };
        result
    }

    /// The selection after the release of `press` at `pos`, when the selection was
    /// `current` before it.
    fn finish(
        &self,
        frame: &Frame<'_>,
        press: &Press,
        pos: Pos2,
        current: Vec<ObjectId>,
    ) -> Vec<ObjectId> {
        if !press.moved {
            return after_click(&current, press.hit, press.shift);
        }
        if press.hit.is_some() {
            return current;
        }
        let Some(geometry) = frame.geometry else {
            return current;
        };
        let inside = if press.lasso.is_empty() {
            let corners = [press.start_world, world_of(frame.view, frame.rect, pos)];
            let Some(rect) = Aabb::from_points(corners) else {
                return current;
            };
            box_select(geometry, rect, &filter_for(frame.mode))
        } else {
            let mut polygon = press.lasso.clone();
            polygon.push(world_of(frame.view, frame.rect, pos));
            lasso_select(geometry, &polygon, &filter_for(frame.mode))
        };
        if press.shift {
            let mut merged = current;
            for id in inside {
                if !merged.contains(&id) {
                    merged.push(id);
                }
            }
            merged
        } else {
            inside
        }
    }

    /// The box or lasso being dragged, in millimetres, or `None` when none is being dragged.
    pub(super) fn rubber_band(&self, rect: Rect, view: &Viewport) -> Option<RubberBand> {
        let press = self.press.as_ref()?;
        if !press.moved || press.hit.is_some() {
            return None;
        }
        let to = world_of(view, rect, press.current);
        if press.lasso.is_empty() {
            return Some(RubberBand::Box {
                from: press.start_world,
                to,
            });
        }
        let mut polygon = press.lasso.clone();
        polygon.push(to);
        Some(RubberBand::Lasso(polygon))
    }
}

/// The curve point edit an Alt-click at `at` (millimetres) asks for: in point mode, a click whose
/// best hit is a line or a spline.
fn curve_point_edit(frame: &Frame<'_>, at: DVec2, tolerance: f64) -> Option<PointEdit> {
    if frame.mode != CanvasMode::Points {
        return None;
    }
    let geometry = frame.geometry?;
    let hit = pick(geometry, at, tolerance, &filter_for(frame.mode), &[])?;
    let PickTarget::Segment { segment, .. } = hit else {
        return None;
    };
    let shape = geometry.edge(segment)?.shape;
    matches!(shape, SegmentShape::Line | SegmentShape::Spline)
        .then_some(PointEdit::CurvePoint { segment, at })
}

/// The piece that owns the object `id`, when the geometry holds both.
fn owner_piece(geometry: Option<&PatternGeometry>, id: ObjectId) -> Option<ObjectId> {
    geometry?.owner(id).map(|owner| owner.piece)
}

/// The selection a frame has reached so far: what an earlier event of the frame asked for, or
/// `selection`.
fn selection_now(result: &Option<Vec<ObjectId>>, selection: &[ObjectId]) -> Vec<ObjectId> {
    result.clone().unwrap_or_else(|| selection.to_vec())
}

/// The object that the select-next command (`forward`) or the select-previous command picks
/// from `selection`, or `None` when there is nothing to step to.
///
/// The candidates are in ascending id order. In piece mode they are the unlocked pieces; in
/// point mode they are the unlocked points of the primary's piece, or of every piece when
/// nothing is selected. Stepping starts after (or before) the primary and wraps; a primary that
/// is not a candidate starts at the first (or last) one.
pub(super) fn cycle(
    geometry: &PatternGeometry,
    mode: CanvasMode,
    selection: &[ObjectId],
    forward: bool,
) -> Option<ObjectId> {
    let primary = selection.last().copied();
    let of_primary = primary
        .and_then(|id| geometry.owner(id))
        .map(|owner| owner.piece);
    let contours = || {
        geometry
            .pieces()
            .iter()
            .filter(|piece| of_primary.is_none_or(|owner| owner == piece.id))
            .flat_map(|piece| std::iter::once(&piece.outline).chain(&piece.internals))
    };
    let candidates: Vec<ObjectId> = match mode {
        CanvasMode::Pieces | CanvasMode::Measure | CanvasMode::Walk => geometry
            .pieces()
            .iter()
            .map(|piece| piece.id)
            .filter(|id| !geometry.is_locked(*id))
            .collect(),
        CanvasMode::Curvature => {
            let segments: BTreeSet<ObjectId> = contours()
                .flat_map(|contour| &contour.edges)
                .map(|edge| edge.segment)
                .filter(|id| !geometry.is_locked(*id))
                .collect();
            segments.into_iter().collect()
        }
        CanvasMode::Points => {
            let points: BTreeSet<ObjectId> = contours()
                .flat_map(|contour| &contour.edges)
                .flat_map(|edge| {
                    [edge.start, edge.end]
                        .into_iter()
                        .chain(edge.via.iter().copied())
                })
                .filter(|id| !geometry.is_locked(*id))
                .collect();
            points.into_iter().collect()
        }
    };
    let count = candidates.len();
    if count == 0 {
        return None;
    }
    let at = primary.and_then(|id| candidates.iter().position(|candidate| *candidate == id));
    let next = match (at, forward) {
        (Some(at), true) => (at + 1) % count,
        (Some(at), false) => (at + count - 1) % count,
        (None, true) => 0,
        (None, false) => count - 1,
    };
    candidates.get(next).copied()
}
