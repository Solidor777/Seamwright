// SPDX-License-Identifier: GPL-3.0-only
//! The transform frame: the box around the selected pieces with eight scale handles, a rotate
//! handle above it and a pivot marker.
//!
//! Dragging a scale handle runs `pattern.scale` once per frame with the factors since the last
//! frame about the pivot, a rotate handle runs `pattern.rotate` with the angle since the last
//! frame, and each run of a drag shares one gesture. Escape cancels the gesture. The pivot marker
//! drags without running a command. The frame is drawn and hit-tested before pieces, so a press on
//! a handle never selects or drags the piece under it.

use std::f64::consts::PI;

use egui::{Event, Key, PointerButton, Pos2, Rect};
use glam::DVec2;
use seamwright_cmd::builtin::pattern::ops::objects_bounds;
use seamwright_cmd::builtin::pattern::{CMD_ROTATE, CMD_SCALE};
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::{GestureId, ObjectId, Value};
use seamwright_geom::Aabb;
use seamwright_render::canvas::{Marker, OverlayInput, PointShape, Viewport};

use super::drag::{Effect, params};
use super::select::{CLICK_SLOP_POINTS, world_of};
use super::shared::CanvasMode;

/// How far above the top edge of the box the rotate handle sits, in screen points.
const ROTATE_HANDLE_POINTS: f64 = 24.0;

/// How close a press must be to a handle to take it, in screen points.
const GRIP_HIT_POINTS: f64 = 7.0;

/// The radius of the hollow centre of the pivot ring, in screen points. A press inside it misses
/// the pivot, so that a press on the piece centre, where the pivot sits by default, drags the
/// piece.
const PIVOT_HOLE_POINTS: f64 = 2.5;

/// The step that Shift snaps a rotation to, in radians: 15 degrees.
const ROTATE_SNAP: f64 = PI / 12.0;

/// The smallest and largest factor of one scale step, matching the range of the scale command.
const SCALE_LIMITS: (f64, f64) = (0.001, 1000.0);

/// The smallest distance from the pivot, in millimetres, that a scale step divides by.
const MIN_LEVER_MM: f64 = 1e-9;

/// A part of the frame that a press can take.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Grip {
    /// A scale handle. Each side is -1 for the low edge, 1 for the high edge and 0 for the middle
    /// of the box; a corner has two non-zero sides and an edge handle has one.
    Scale {
        /// The horizontal side.
        x: i8,
        /// The vertical side.
        y: i8,
    },
    /// The rotate handle.
    Rotate,
    /// The pivot marker.
    Pivot,
}

/// Where the parts of the frame are for one selection.
struct Layout {
    /// The box around the selected pieces, in millimetres.
    bounds: Aabb,
    /// The pivot, in millimetres.
    pivot: DVec2,
    /// The scale handles, corners first, with their positions in millimetres.
    scale: Vec<(Grip, DVec2)>,
    /// The rotate handle, in millimetres.
    rotate: DVec2,
}

/// The position of the rotate handle of a frame around `bounds` at the zoom `zoom` in points per
/// millimetre, in millimetres: above the top edge, on its centre line.
pub(crate) fn rotate_handle(bounds: Aabb, zoom: f64) -> DVec2 {
    DVec2::new(
        bounds.centre().x,
        bounds.max.y + ROTATE_HANDLE_POINTS / zoom,
    )
}

/// The position on `bounds` of the side pair (`x`, `y`) of a scale handle.
fn side_point(bounds: Aabb, x: i8, y: i8) -> DVec2 {
    let pick = |side: i8, low: f64, high: f64| match side {
        -1 => low,
        1 => high,
        _ => (low + high) / 2.0,
    };
    DVec2::new(
        pick(x, bounds.min.x, bounds.max.x),
        pick(y, bounds.min.y, bounds.max.y),
    )
}

/// The scale handles of `bounds`, corners before edges so that a corner wins a tie.
fn scale_grips(bounds: Aabb) -> Vec<(Grip, DVec2)> {
    let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
    let edges = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    corners
        .into_iter()
        .chain(edges)
        .map(|(x, y)| (Grip::Scale { x, y }, side_point(bounds, x, y)))
        .collect()
}

/// The part of the frame that the press at `at` millimetres takes, within `tolerance`
/// millimetres. The pivot wins over the rotate handle, and that over the scale handles.
fn grip_at(layout: &Layout, at: DVec2, tolerance: f64) -> Option<Grip> {
    let near = |point: DVec2| point.distance(at) <= tolerance;
    let hole = tolerance * PIVOT_HOLE_POINTS / GRIP_HIT_POINTS;
    if near(layout.pivot) && layout.pivot.distance(at) > hole {
        return Some(Grip::Pivot);
    }
    if near(layout.rotate) {
        return Some(Grip::Rotate);
    }
    layout
        .scale
        .iter()
        .find(|(_, point)| near(*point))
        .map(|(grip, _)| *grip)
}

/// `angle` in radians brought into `(-PI, PI]`.
fn wrapped(angle: f64) -> f64 {
    let turned = (angle + PI).rem_euclid(2.0 * PI) - PI;
    if turned <= -PI { PI } else { turned }
}

/// What one frame of the canvas gives the frame logic.
pub(super) struct FrameInput<'a> {
    /// The input events of the frame, oldest first.
    pub(super) events: &'a [Event],
    /// The canvas area on screen.
    pub(super) rect: Rect,
    /// The part of the pattern plane shown.
    pub(super) view: &'a Viewport,
    /// The geometry of the shown document, if any.
    pub(super) geometry: Option<&'a PatternGeometry>,
    /// What a click picks. The frame shows only in piece mode.
    pub(super) mode: CanvasMode,
    /// The selection now.
    pub(super) selection: &'a [ObjectId],
    /// The pointer position, when the pointer is over the canvas and nothing covers it.
    pub(super) pointer: Option<Pos2>,
    /// Whether a press may start a gesture: no pan gesture is held.
    pub(super) active: bool,
    /// Whether a tool runs. A running tool owns the primary button.
    pub(super) tool_running: bool,
    /// Whether Shift is held.
    pub(super) shift: bool,
}

/// What a frame of the transform frame logic produced.
pub(super) struct FrameOutput {
    /// What the gestures ask the shell to do, in order.
    pub(super) effects: Vec<Effect>,
    /// Whether a handle holds the primary button, or took a press in this frame, so that
    /// selection and object drags must not read it.
    pub(super) grabbed: bool,
}

/// A held primary button that went down on a part of the frame.
struct Hold {
    /// The part that took the press.
    grip: Grip,
    /// Where the button went down, on screen.
    start: Pos2,
    /// Where the pointer is now, on screen.
    current: Pos2,
    /// Whether the pointer has moved beyond the click slop.
    moved: bool,
    /// The pivot at the press, in millimetres. It stays fixed for the whole gesture.
    pivot: DVec2,
    /// The pointer position of the last scale step, in millimetres.
    previous: DVec2,
    /// The direction of the pointer from the pivot at the last rotate step, in radians.
    last_angle: f64,
    /// The turn of the pointer since the press, in radians.
    total_turn: f64,
    /// The turn the document already holds, in radians.
    applied_turn: f64,
    /// The pieces the gesture transforms.
    pieces: Vec<ObjectId>,
    /// The gesture of the drag, once it has started.
    gesture: Option<GestureId>,
    /// Whether Escape ended the gesture. The button stays held until its release.
    cancelled: bool,
}

/// What the canvas remembers between frames about the transform frame.
#[derive(Default)]
pub(super) struct FrameState {
    /// The pivot the user dragged, or `None` for the centre of the box.
    pivot: Option<DVec2>,
    /// The selection the pivot belongs to.
    selection: Vec<ObjectId>,
    /// The held primary button, if it went down on a part of the frame.
    hold: Option<Hold>,
}

impl FrameState {
    /// The selected pieces and the layout of their frame, or `None` when the frame is not shown:
    /// no selected piece, a locked selected piece, or no box.
    fn layout(
        &self,
        geometry: &PatternGeometry,
        selection: &[ObjectId],
        zoom: f64,
    ) -> Option<(Vec<ObjectId>, Layout)> {
        let pieces: Vec<ObjectId> = selection
            .iter()
            .copied()
            .filter(|&id| geometry.piece(id).is_some())
            .collect();
        if pieces.is_empty() || pieces.iter().any(|&id| geometry.is_locked(id)) {
            return None;
        }
        let bounds = objects_bounds(geometry, &pieces)?;
        let pivot = self
            .hold
            .as_ref()
            .map(|hold| hold.pivot)
            .or(self.pivot)
            .unwrap_or_else(|| bounds.centre());
        let layout = Layout {
            bounds,
            pivot,
            scale: scale_grips(bounds),
            rotate: rotate_handle(bounds, zoom),
        };
        Some((pieces, layout))
    }

    /// Reads the events of `input` and returns what the handle gestures ask for.
    pub(super) fn update(&mut self, input: &FrameInput<'_>) -> FrameOutput {
        let mut output = FrameOutput {
            effects: Vec::new(),
            grabbed: false,
        };
        if self.selection != input.selection {
            self.selection = input.selection.to_vec();
            self.pivot = None;
        }
        let shown = match (input.mode, input.geometry) {
            (CanvasMode::Pieces, Some(geometry)) => {
                self.layout(geometry, input.selection, input.view.zoom)
            }
            _ => None,
        };
        let Some((pieces, layout)) = shown else {
            self.hold = None;
            return output;
        };
        let tolerance = GRIP_HIT_POINTS / input.view.zoom;
        let mut released = false;
        for event in input.events {
            match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers,
                } if input.active
                    && input.pointer.is_some()
                    && input.rect.contains(*pos)
                    && !input.tool_running
                    && !modifiers.alt =>
                {
                    let at = world_of(input.view, input.rect, *pos);
                    if let Some(grip) = grip_at(&layout, at, tolerance) {
                        output.grabbed = true;
                        self.hold = Some(Hold {
                            grip,
                            start: *pos,
                            current: *pos,
                            moved: false,
                            pivot: layout.pivot,
                            previous: at,
                            last_angle: (at - layout.pivot).to_angle(),
                            total_turn: 0.0,
                            applied_turn: 0.0,
                            pieces: pieces.clone(),
                            gesture: None,
                            cancelled: false,
                        });
                    }
                }
                Event::PointerMoved(pos) => {
                    if let Some(hold) = &mut self.hold {
                        hold.current = *pos;
                        hold.moved |= (*pos - hold.start).length() >= CLICK_SLOP_POINTS;
                    }
                }
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    ..
                } => {
                    if let Some(hold) = &mut self.hold {
                        hold.current = *pos;
                        hold.moved |= (*pos - hold.start).length() >= CLICK_SLOP_POINTS;
                        released = true;
                    }
                }
                Event::Key {
                    key: Key::Escape,
                    pressed: true,
                    ..
                } => {
                    if let Some(hold) = &mut self.hold
                        && !hold.cancelled
                    {
                        hold.cancelled = true;
                        if let Some(gesture) = hold.gesture {
                            output.effects.push(Effect::Cancel(gesture));
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(hold) = &mut self.hold {
            output.grabbed = true;
            if hold.moved && !hold.cancelled {
                let cursor = world_of(input.view, input.rect, hold.current);
                match hold.grip {
                    Grip::Pivot => self.pivot = Some(cursor),
                    Grip::Scale { x, y } => {
                        hold.scale_step(cursor, (x, y), input.shift, &mut output.effects)
                    }
                    Grip::Rotate => hold.rotate_step(cursor, input.shift, &mut output.effects),
                }
            }
        }
        if released {
            self.hold = None;
        }
        output
    }

    /// Adds the frame of the selected pieces to the overlay `input`: the box, the stem and the
    /// handles. Nothing is added when the frame is not shown.
    pub(super) fn draw(
        &self,
        overlay: &mut OverlayInput,
        geometry: &PatternGeometry,
        selection: &[ObjectId],
        mode: CanvasMode,
        view: &Viewport,
    ) {
        if mode != CanvasMode::Pieces {
            return;
        }
        let Some((_, layout)) = self.layout(geometry, selection, view.zoom) else {
            return;
        };
        let bounds = layout.bounds;
        let corners = vec![
            bounds.min,
            DVec2::new(bounds.max.x, bounds.min.y),
            bounds.max,
            DVec2::new(bounds.min.x, bounds.max.y),
        ];
        overlay.preview_lines.push((corners, true));
        let top = DVec2::new(bounds.centre().x, bounds.max.y);
        overlay
            .preview_lines
            .push((vec![top, layout.rotate], false));
        for (_, at) in &layout.scale {
            overlay.markers.push(Marker {
                at: *at,
                shape: PointShape::Square,
            });
        }
        overlay.markers.push(Marker {
            at: layout.rotate,
            shape: PointShape::Disc,
        });
        overlay.markers.push(Marker {
            at: layout.pivot,
            shape: PointShape::Ring,
        });
    }
}

impl Hold {
    /// The gesture of this hold, started on first use.
    fn gesture(&mut self) -> GestureId {
        *self.gesture.get_or_insert_with(GestureId::fresh)
    }

    /// Queues the scale that follows the pointer from its last step to `cursor`, about the
    /// pivot. A side of the box scales its axis only; Shift gives a corner one factor for both
    /// axes. An axis whose pointer crossed the pivot waits until the pointer is back on its side.
    fn scale_step(
        &mut self,
        cursor: DVec2,
        sides: (i8, i8),
        shift: bool,
        effects: &mut Vec<Effect>,
    ) {
        let mut factors = DVec2::ONE;
        let mut next = self.previous;
        for (axis, side) in [(0, sides.0), (1, sides.1)] {
            if side == 0 {
                continue;
            }
            let before = self.previous[axis] - self.pivot[axis];
            let after = cursor[axis] - self.pivot[axis];
            if before.abs() > MIN_LEVER_MM && after * before > 0.0 {
                factors[axis] = (after / before).clamp(SCALE_LIMITS.0, SCALE_LIMITS.1);
                next[axis] = cursor[axis];
            }
        }
        if shift && sides.0 != 0 && sides.1 != 0 {
            let both = if (factors.x - 1.0).abs() >= (factors.y - 1.0).abs() {
                factors.x
            } else {
                factors.y
            };
            factors = DVec2::splat(both);
            next = cursor;
        }
        self.previous = next;
        if factors == DVec2::ONE {
            return;
        }
        let gesture = self.gesture();
        effects.push(Effect::Run {
            command: CMD_SCALE,
            params: params(&[
                ("objects", Value::RefList(self.pieces.clone())),
                ("x", Value::number(factors.x)),
                ("y", Value::number(factors.y)),
                ("pivot_mode", Value::Choice("point".to_owned())),
                ("pivot", Value::Point(self.pivot)),
            ]),
            gesture,
        });
    }

    /// Queues the rotation that brings the pieces to the pointer's direction from the pivot. With
    /// Shift the total turn since the press snaps to `ROTATE_SNAP`.
    fn rotate_step(&mut self, cursor: DVec2, shift: bool, effects: &mut Vec<Effect>) {
        let offset = cursor - self.pivot;
        if offset == DVec2::ZERO {
            return;
        }
        let angle = offset.to_angle();
        self.total_turn += wrapped(angle - self.last_angle);
        self.last_angle = angle;
        let target = if shift {
            (self.total_turn / ROTATE_SNAP).round() * ROTATE_SNAP
        } else {
            self.total_turn
        };
        let delta = target - self.applied_turn;
        if delta == 0.0 {
            return;
        }
        self.applied_turn = target;
        let gesture = self.gesture();
        effects.push(Effect::Run {
            command: CMD_ROTATE,
            params: params(&[
                ("objects", Value::RefList(self.pieces.clone())),
                ("angle", Value::rad(delta)),
                ("pivot_mode", Value::Choice("point".to_owned())),
                ("pivot", Value::Point(self.pivot)),
            ]),
            gesture,
        });
    }
}
