// SPDX-License-Identifier: GPL-3.0-only
//! Dragging objects on the canvas: a primary press on an object followed by movement beyond the
//! click slop moves the selection, one `pattern.move` run per frame in one gesture, so the whole
//! drag is one undo step. Escape cancels the gesture and restores the document.
//!
//! A press on an object that is not selected selects that object first. The drag moves the
//! selection when the pressed object belongs to it, else the pressed object alone. Shift
//! constrains the total offset from the press to the nearest 45 degree direction.

use std::f64::consts::FRAC_PI_4;

use egui::{Event, Key, PointerButton, Pos2, Rect};
use glam::DVec2;
use seamwright_cmd::builtin::pattern::CMD_MOVE;
use seamwright_doc::pattern::PatternGeometry;
use seamwright_doc::{GestureId, ObjectId, ParamName, ParamValues, Value};
use seamwright_render::canvas::snap::constrain_angle;
use seamwright_render::canvas::{PickTarget, Viewport, pick, target_id};

use super::command_id;
use super::select::{CLICK_SLOP_POINTS, filter_for, tolerance_mm, world_of};
use super::shared::CanvasMode;
use crate::PanelContext;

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
    /// The part of the pattern plane shown.
    pub(super) view: &'a Viewport,
    /// The geometry of the shown document, if any.
    pub(super) geometry: Option<&'a PatternGeometry>,
    /// What a press picks.
    pub(super) mode: CanvasMode,
    /// The selection now.
    pub(super) selection: &'a [ObjectId],
    /// The pointer position, when the pointer is over the canvas and nothing covers it.
    pub(super) pointer: Option<Pos2>,
    /// Whether a press may start a gesture: no pan gesture is held and no handle took the press.
    pub(super) active: bool,
    /// Whether a tool runs. A running tool owns the primary button.
    pub(super) tool_running: bool,
    /// Whether Shift is held.
    pub(super) shift: bool,
}

/// A held primary button that went down on an object.
struct Hold {
    /// Where the button went down, on screen.
    start: Pos2,
    /// The pattern point under the press, in millimetres.
    start_world: DVec2,
    /// Where the pointer is now, on screen.
    current: Pos2,
    /// The object the press picked.
    hit: PickTarget,
    /// Whether the pointer has moved beyond the click slop.
    moved: bool,
    /// The gesture of the drag, once it has started.
    gesture: Option<GestureId>,
    /// The objects the drag moves, once it has started.
    objects: Vec<ObjectId>,
    /// The offset from the press that the document already holds, in millimetres.
    applied: DVec2,
    /// Whether Escape ended the drag. The button stays held until its release.
    cancelled: bool,
}

/// What the canvas remembers between frames about dragging objects.
#[derive(Default)]
pub(super) struct DragState {
    /// The held primary button, if it went down on an object.
    hold: Option<Hold>,
}

impl DragState {
    /// Reads the events of `frame` and returns what they ask for, oldest first.
    pub(super) fn update(&mut self, frame: &DragFrame<'_>) -> Vec<Effect> {
        let mut effects = Vec::new();
        let mut released = false;
        for event in frame.events {
            match event {
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers,
                } if frame.active
                    && frame.pointer.is_some()
                    && frame.rect.contains(*pos)
                    && !frame.tool_running
                    && !modifiers.alt =>
                {
                    let at = world_of(frame.view, frame.rect, *pos);
                    let hit = frame.geometry.and_then(|geometry| {
                        pick(
                            geometry,
                            at,
                            tolerance_mm(frame.view),
                            &filter_for(frame.mode),
                            &[],
                        )
                    });
                    self.hold = hit.map(|hit| Hold {
                        start: *pos,
                        start_world: at,
                        current: *pos,
                        hit,
                        moved: false,
                        gesture: None,
                        objects: Vec::new(),
                        applied: DVec2::ZERO,
                        cancelled: false,
                    });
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
                            effects.push(Effect::Cancel(gesture));
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(hold) = &mut self.hold
            && hold.moved
            && !hold.cancelled
        {
            hold.step(frame, &mut effects);
        }
        if released {
            self.hold = None;
        }
        effects
    }
}

impl Hold {
    /// Queues the move that brings the objects to the pointer: the first step also starts the
    /// gesture and selects the pressed object when it is not selected.
    fn step(&mut self, frame: &DragFrame<'_>, effects: &mut Vec<Effect>) {
        let gesture = match self.gesture {
            Some(gesture) => gesture,
            None => {
                let pressed = target_id(self.hit);
                self.objects = if frame.selection.contains(&pressed) {
                    frame.selection.to_vec()
                } else {
                    effects.push(Effect::Select(vec![pressed]));
                    vec![pressed]
                };
                let gesture = GestureId::fresh();
                self.gesture = Some(gesture);
                gesture
            }
        };
        let cursor = world_of(frame.view, frame.rect, self.current);
        let offset = if frame.shift {
            constrain_angle(self.start_world, cursor, FRAC_PI_4) - self.start_world
        } else {
            cursor - self.start_world
        };
        let delta = offset - self.applied;
        if delta == DVec2::ZERO {
            return;
        }
        self.applied = offset;
        effects.push(Effect::Run {
            command: CMD_MOVE,
            params: params(&[
                ("objects", Value::RefList(self.objects.clone())),
                ("delta", Value::Point(delta)),
            ]),
            gesture,
        });
    }
}
