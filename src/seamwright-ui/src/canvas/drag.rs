// SPDX-License-Identifier: GPL-3.0-only
//! Dragging objects on the canvas: a primary press on an object followed by movement beyond the
//! click slop moves the selection, one `pattern.move` run per frame in one gesture, so the whole
//! drag is one undo step. Escape cancels the gesture and restores the document.
//!
//! A press on an object that is not selected selects that object first. The drag moves the
//! selection when the pressed object belongs to it, else the pressed object alone. Shift
//! constrains the total offset from the press to the nearest 45 degree direction.
//!
//! The grabbed point is the position that snaps. When the press lands on a vertex, curve point or
//! handle it is that point's own position moved by the drag, so a point pressed off-centre still
//! lands exactly on its target; otherwise it is the press position plus the offset. While the drag runs the canvas shows
//! the snap candidate for it; the release moves the objects once more, in the same gesture, so
//! the grabbed point lands on the candidate. Objects being dragged are never snapping targets.
//!
//! An end of a selected seam moves with `sewing.move_end` to the place on its side's contour
//! nearest the pointer, one run per frame in one gesture. A move that would change the side's
//! length by more than half the contour's length is not sent, so an end does not jump past the
//! other end. A seam does not move by its line.
//!
//! A guide moves along its normal with `pattern.move_guide` and does not snap. Releasing it
//! outside the part of the canvas that holds guides cancels the gesture and deletes the guide.

use std::f64::consts::FRAC_PI_4;

use egui::{Event, Pos2, Rect};
use glam::{DVec2, dvec2};
use std::collections::BTreeSet;

use seamwright_cmd::builtin::pattern::{
    CMD_BEND_SEGMENT, CMD_MOVE, CMD_MOVE_GUIDE, CMD_SET_HANDLE,
};
use seamwright_cmd::builtin::{CMD_DELETE, CMD_MOVE_SEAM_END};
use seamwright_doc::pattern::{PatternGeometry, SideGeom, nearest_place};
use seamwright_doc::sewing::{SeamEnd, SeamView};
use seamwright_doc::{Document, GestureId, ObjectId, ParamName, ParamValues, Value};
use seamwright_render::canvas::snap::constrain_angle;
use seamwright_render::canvas::{
    HandleEnd, PickTarget, SeamHit, Viewport, handle_point, target_id,
};

use super::command_id;
use super::guides::{delete_params, move_params};
use super::hold::{Hold, PressGate, read_events};
use super::select::{Under, under, world_of};
use super::shared::CanvasMode;
use super::snapping::{Snapper, Source, excluded};
use crate::PanelContext;

/// The tolerance in millimetres at which the outlines kept for reference are flattened.
const REFERENCE_FLATTEN_MM: f64 = 0.1;

/// What a drag or a handle gesture asks the shell to do, in order.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Effect {
    /// Make these objects the selection.
    Select(Vec<ObjectId>),
    /// Run a command as a step of a gesture.
    Run {
        /// The command id.
        command: &'static str,
        /// The parameters of the run.
        params: ParamValues,
        /// The gesture the run belongs to.
        gesture: GestureId,
    },
    /// Cancel a gesture, restoring the document as it was before its first run.
    Cancel(GestureId),
}

/// The parameters named by `entries`.
pub(super) fn params(entries: &[(&str, Value)]) -> ParamValues {
    entries
        .iter()
        .map(|(name, value)| {
            let name = ParamName::new(name).expect("the parameter names of this module are valid");
            (name, value.clone())
        })
        .collect()
}

/// Queues `effects` on `cx`, in order.
pub(super) fn apply(effects: Vec<Effect>, cx: &mut PanelContext<'_>) {
    for effect in effects {
        match effect {
            Effect::Select(ids) => cx.set_selection(seamwright_cmd::Selection::from_ids(ids)),
            Effect::Run {
                command,
                params,
                gesture,
            } => cx.run_command(command_id(command), params, Some(gesture)),
            Effect::Cancel(gesture) => cx.cancel_gesture(gesture),
        }
    }
}

/// What one frame of the canvas gives the drag logic.
pub(super) struct DragFrame<'a> {
    /// The input events of the frame, oldest first.
    pub(super) events: &'a [Event],
    /// The canvas area on screen.
    pub(super) rect: Rect,
    /// The part of the canvas that holds guides: the area inside the rulers when they show.
    pub(super) inner: Rect,
    /// The part of the pattern plane shown.
    pub(super) view: &'a Viewport,
    /// The geometry of the shown document, if any.
    pub(super) geometry: Option<&'a PatternGeometry>,
    /// What a press picks.
    pub(super) mode: CanvasMode,
    /// The selection now.
    pub(super) selection: &'a [ObjectId],
    /// The document whose seams can be picked, or `None` while they are hidden.
    pub(super) seams: Option<&'a Document>,
    /// The pointer position, when the pointer is over the canvas and nothing covers it.
    pub(super) pointer: Option<Pos2>,
    /// Whether a press may start a gesture: no pan gesture is held and no handle took the press.
    pub(super) active: bool,
    /// Whether a tool runs. A running tool owns the primary button.
    pub(super) tool_running: bool,
    /// Whether Shift is held.
    pub(super) shift: bool,
    /// Snaps the grabbed point.
    pub(super) snap: Snapper<'a>,
}

/// What a press on an object took, and what its drag has done so far.
struct Pressed {
    /// The pattern point under the press, in millimetres.
    start_world: DVec2,
    /// The object the press picked, or the seam end it took.
    hit: Under,
    /// The own position of the pressed vertex, curve point or handle minus the press position,
    /// in millimetres; zero for any other press.
    grab_offset: DVec2,
    /// The objects the drag moves, once it has started.
    objects: Vec<ObjectId>,
    /// The offset from the press that the document already holds, in millimetres.
    applied: DVec2,
    /// The handle offset the document already holds, in millimetres, once a handle drag has run.
    handle_offset: Option<DVec2>,
    /// The point in millimetres the segment was last bent through, once a bend has run.
    bent_to: Option<DVec2>,
    /// The distance in millimetres along its normal that a dragged guide already holds.
    guide_moved: f64,
    /// The objects and everything they own, which the grabbed point does not snap to. Empty
    /// until the drag starts.
    exclude: BTreeSet<ObjectId>,
    /// The grabbed point in millimetres: the pressed point's own position moved by the drag, or
    /// the press position plus the offset for any other press. `None` until the drag starts, and
    /// for a bend.
    grabbed: Option<DVec2>,
}

/// What the canvas remembers between frames about dragging objects.
#[derive(Default)]
pub(super) struct DragState {
    /// The held primary button, if it went down on an object.
    hold: Option<Hold<Pressed>>,
    /// The outlines of the pieces a point or handle drag changes, as they were when it started,
    /// each as a closed polyline in millimetres. Empty when no such drag runs.
    reference: Vec<Vec<DVec2>>,
}

impl DragState {
    /// Reads the events of `frame` and returns what they ask for, oldest first.
    pub(super) fn update(&mut self, frame: &DragFrame<'_>) -> Vec<Effect> {
        let mut effects = Vec::new();
        let gate = PressGate {
            rect: frame.rect,
            pointer: frame.pointer,
            active: frame.active,
            tool_running: frame.tool_running,
        };
        let released = read_events(&mut self.hold, frame.events, &gate, &mut effects, |pos| {
            let at = world_of(frame.view, frame.rect, pos);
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
            })?;
            if matches!(hit, Under::Seam(SeamHit { end: None, .. })) {
                return None;
            }
            let grab_offset = frame
                .geometry
                .and_then(|geometry| own_position(geometry, hit))
                .map_or(DVec2::ZERO, |own| own - at);
            Some(Pressed {
                start_world: at,
                hit,
                grab_offset,
                objects: Vec::new(),
                applied: DVec2::ZERO,
                handle_offset: None,
                bent_to: None,
                guide_moved: 0.0,
                exclude: BTreeSet::new(),
                grabbed: None,
            })
        });
        if let Some(hold) = &mut self.hold
            && hold.is_running()
        {
            if released && let Some(guide) = dropped_guide(hold, frame) {
                if let Some(gesture) = hold.gesture {
                    effects.push(Effect::Cancel(gesture));
                }
                effects.push(Effect::Run {
                    command: CMD_DELETE,
                    params: delete_params(guide),
                    gesture: GestureId::fresh(),
                });
            } else {
                step(hold, frame, &mut self.reference, &mut effects);
                if released {
                    correct(hold, frame, &mut effects);
                }
            }
        }
        if released {
            self.hold = None;
        }
        if !self.hold.as_ref().is_some_and(Hold::is_running) {
            self.reference.clear();
        }
        effects
    }

    /// The grabbed point of the running drag in millimetres, the objects the drag leaves out of
    /// snapping and what is grabbed, or `None` when no drag runs or its grabbed point does not
    /// snap.
    pub(super) fn probe(&self) -> Option<(DVec2, &BTreeSet<ObjectId>, Source)> {
        let hold = self.hold.as_ref().filter(|hold| hold.is_running())?;
        let source = match hold.data.hit {
            Under::Object(PickTarget::Piece(_) | PickTarget::Contour(_)) => Source::Piece,
            _ => Source::Point,
        };
        hold.data.grabbed.map(|at| (at, &hold.data.exclude, source))
    }

    /// The outlines of the pieces the running point or handle drag changes, as they were when it
    /// started.
    pub(super) fn reference(&self) -> &[Vec<DVec2>] {
        &self.reference
    }
}

/// The position in millimetres of the vertex, curve point or handle that `hit` is, or [`None`] for
/// any other target.
fn own_position(geometry: &PatternGeometry, hit: Under) -> Option<DVec2> {
    match hit {
        Under::Object(PickTarget::Point(id)) => geometry.point(id),
        Under::Object(PickTarget::Handle { segment, end }) => handle_point(geometry, segment, end),
        _ => None,
    }
}

/// The outlines of the pieces that own the objects `objects`, flattened.
fn outlines_of(geometry: &PatternGeometry, objects: &[ObjectId]) -> Vec<Vec<DVec2>> {
    let pieces: BTreeSet<ObjectId> = objects
        .iter()
        .filter_map(|id| {
            geometry
                .piece(*id)
                .map(|piece| piece.id)
                .or_else(|| geometry.owner(*id).map(|owner| owner.piece))
        })
        .collect();
    pieces
        .into_iter()
        .filter_map(|id| geometry.piece(id))
        .map(|piece| piece.outline.path.flatten(REFERENCE_FLATTEN_MM))
        .collect()
}

/// Queues the `pattern.set_handle` run that puts the handle `end` of `segment` at the point
/// `target` in millimetres.
fn handle_step(
    hold: &mut Hold<Pressed>,
    frame: &DragFrame<'_>,
    (segment, end): (ObjectId, HandleEnd),
    target: DVec2,
    effects: &mut Vec<Effect>,
) {
    let gesture = hold.gesture();
    let Some(edge) = frame.geometry.and_then(|geometry| geometry.edge(segment)) else {
        return;
    };
    let anchor = match end {
        HandleEnd::Start => edge.start,
        HandleEnd::End => edge.end,
    };
    let Some(anchor) = frame.geometry.and_then(|geometry| geometry.point(anchor)) else {
        return;
    };
    let offset = target - anchor;
    if hold.data.handle_offset == Some(offset) {
        return;
    }
    hold.data.handle_offset = Some(offset);
    let end = match end {
        HandleEnd::Start => "start",
        HandleEnd::End => "end",
    };
    effects.push(Effect::Run {
        command: CMD_SET_HANDLE,
        params: params(&[
            ("segment", Value::Ref(Some(segment))),
            ("end", Value::Choice(end.to_owned())),
            ("offset", Value::Point(offset)),
        ]),
        gesture,
    });
}

/// Queues the `pattern.bend_segment` run that bends the pressed segment through the pointer, at the
/// length fraction the press hit. A press on anything but a segment does nothing.
fn bend_step(hold: &mut Hold<Pressed>, frame: &DragFrame<'_>, effects: &mut Vec<Effect>) {
    let Under::Object(PickTarget::Segment { segment, t, .. }) = hold.data.hit else {
        return;
    };
    let gesture = hold.gesture();
    let cursor = world_of(frame.view, frame.rect, hold.current);
    if hold.data.bent_to == Some(cursor) {
        return;
    }
    hold.data.bent_to = Some(cursor);
    effects.push(Effect::Run {
        command: CMD_BEND_SEGMENT,
        params: params(&[
            ("segment", Value::Ref(Some(segment))),
            ("t", Value::number(t)),
            ("to", Value::Point(cursor)),
        ]),
        gesture,
    });
}

/// The guide a released drag drops outside the part of the canvas that holds guides, if the
/// running drag holds one.
fn dropped_guide(hold: &Hold<Pressed>, frame: &DragFrame<'_>) -> Option<ObjectId> {
    match hold.data.hit {
        Under::Object(PickTarget::Guide(guide)) if !frame.inner.contains(hold.current) => {
            Some(guide)
        }
        _ => None,
    }
}

/// Queues the `pattern.move_guide` run that brings the pressed guide to the pointer's distance
/// along the guide's normal from where the press went down.
fn guide_step(
    hold: &mut Hold<Pressed>,
    frame: &DragFrame<'_>,
    guide: ObjectId,
    effects: &mut Vec<Effect>,
) {
    let Some(angle) = frame
        .geometry
        .and_then(|geometry| geometry.guides().iter().find(|view| view.id == guide))
        .map(|view| view.angle)
    else {
        return;
    };
    let normal = dvec2(-angle.sin(), angle.cos());
    let cursor = world_of(frame.view, frame.rect, hold.current);
    let total = normal.dot(cursor - hold.data.start_world);
    let delta = total - hold.data.guide_moved;
    if delta == 0.0 {
        return;
    }
    hold.data.guide_moved = total;
    let gesture = hold.gesture();
    effects.push(Effect::Run {
        command: CMD_MOVE_GUIDE,
        params: move_params(guide, delta),
        gesture,
    });
}

/// Queues the `sewing.move_end` run that brings the pressed end `end` of a seam's side to the
/// place on the side's contour nearest the pointer. Nothing is queued when the end is there
/// already, or when the move would change the side's length by more than half the contour's.
fn seam_step(
    hold: &mut Hold<Pressed>,
    frame: &DragFrame<'_>,
    (hit, end): (SeamHit, SeamEnd),
    effects: &mut Vec<Effect>,
) {
    let (Some(geometry), Some(document)) = (frame.geometry, frame.seams) else {
        return;
    };
    let Some(seam) = document
        .object(hit.seam)
        .and_then(|object| SeamView::read(object).ok())
    else {
        return;
    };
    let side = seam.sides[hit.side];
    let Some(contour) = geometry.contour(side.contour) else {
        return;
    };
    let cursor = world_of(frame.view, frame.rect, hold.current);
    let (place, _) = nearest_place(contour, cursor);
    let mut moved = side;
    let name = match end {
        SeamEnd::From => {
            moved.from = place;
            "from"
        }
        SeamEnd::To => {
            moved.to = place;
            "to"
        }
    };
    if moved == side {
        return;
    }
    let (Some(now), Some(then)) = (
        SideGeom::read(geometry, &side),
        SideGeom::read(geometry, &moved),
    ) else {
        return;
    };
    if (then.length_mm() - now.length_mm()).abs() > contour.path.length() / 2.0 {
        return;
    }
    let gesture = hold.gesture();
    effects.push(Effect::Run {
        command: CMD_MOVE_SEAM_END,
        params: params(&[
            ("seam", Value::Ref(Some(hit.seam))),
            ("side", Value::Int(hit.side as i64)),
            ("end", Value::Choice(name.to_owned())),
            ("segment", Value::Ref(Some(place.segment))),
            ("at", Value::number(place.fraction)),
        ]),
        gesture,
    });
}

/// Queues the move that brings the objects to the pointer, or the handle change when the press
/// was on a handle: the first step also starts the gesture, selects the pressed object when it is
/// not selected and, in point mode, keeps the outlines of the pieces it changes in `reference`.
fn step(
    hold: &mut Hold<Pressed>,
    frame: &DragFrame<'_>,
    reference: &mut Vec<Vec<DVec2>>,
    effects: &mut Vec<Effect>,
) {
    let target = match hold.data.hit {
        Under::Seam(hit) => {
            if let Some(end) = hit.end {
                seam_step(hold, frame, (hit, end), effects);
            }
            return;
        }
        Under::Object(target) => target,
    };
    let first = hold.gesture.is_none();
    if first {
        let pressed = target_id(target);
        hold.data.objects = if frame.selection.contains(&pressed) {
            frame.selection.to_vec()
        } else {
            effects.push(Effect::Select(vec![pressed]));
            vec![pressed]
        };
        if frame.mode == CanvasMode::Points
            && let Some(geometry) = frame.geometry
        {
            *reference = outlines_of(geometry, &hold.data.objects);
        }
        if let Some(geometry) = frame.geometry {
            hold.data.exclude = excluded(geometry, &hold.data.objects);
        }
    }
    if let PickTarget::Guide(guide) = target {
        guide_step(hold, frame, guide, effects);
        return;
    }
    if let PickTarget::Handle { segment, end } = target {
        let target = world_of(frame.view, frame.rect, hold.current) + hold.data.grab_offset;
        hold.data.grabbed = Some(target);
        handle_step(hold, frame, (segment, end), target, effects);
        return;
    }
    if frame.mode == CanvasMode::Curvature {
        bend_step(hold, frame, effects);
        return;
    }
    let gesture = hold.gesture();
    let start = hold.data.start_world;
    let cursor = world_of(frame.view, frame.rect, hold.current);
    let offset = if frame.shift {
        constrain_angle(start, cursor, FRAC_PI_4) - start
    } else {
        cursor - start
    };
    hold.data.grabbed = Some(start + offset + hold.data.grab_offset);
    let delta = offset - hold.data.applied;
    if delta == DVec2::ZERO {
        return;
    }
    hold.data.applied = offset;
    effects.push(Effect::Run {
        command: CMD_MOVE,
        params: params(&[
            ("objects", Value::RefList(hold.data.objects.clone())),
            ("delta", Value::Point(delta)),
        ]),
        gesture,
    });
}

/// Queues the final correction of a released drag: the move, or the handle change, that brings the
/// grabbed point onto its snap candidate. Nothing is queued when no candidate applies.
fn correct(hold: &mut Hold<Pressed>, frame: &DragFrame<'_>, effects: &mut Vec<Effect>) {
    let Some(grabbed) = hold.data.grabbed else {
        return;
    };
    let snapped = frame.snap.snap(grabbed, &hold.data.exclude).point;
    if snapped == grabbed {
        return;
    }
    if let Under::Object(PickTarget::Handle { segment, end }) = hold.data.hit {
        handle_step(hold, frame, (segment, end), snapped, effects);
        return;
    }
    let delta = snapped - grabbed;
    hold.data.applied += delta;
    let gesture = hold.gesture();
    effects.push(Effect::Run {
        command: CMD_MOVE,
        params: params(&[
            ("objects", Value::RefList(hold.data.objects.clone())),
            ("delta", Value::Point(delta)),
        ]),
        gesture,
    });
}
